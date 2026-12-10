//! Zero-dependency Go subprocess shim emitter:
//! - Custom `ByteArray` JSON number-array marshaler (matches Rust `serde_json` `Vec<u8>`)
//! - Content-addressed cache extraction for `//go:embed` binaries (zero `/tmp` leaks)

use std::fmt::Write as _;

use poly_core_ir::{IrManifest, LatticeType};

use crate::emit::common::{
    ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice, sanitize_line_doc, to_pascal,
};
use crate::generator::{CodegenError, GeneratedFile, Generator};

pub struct GoShimGenerator;

impl Generator for GoShimGenerator {
    fn name(&self) -> &'static str {
        "go"
    }

    fn generate(&self, ir: &IrManifest) -> Result<Vec<GeneratedFile>, CodegenError> {
        let mut out = String::new();
        writeln!(out, "// {GENERATED_NOTICE}").unwrap();
        writeln!(out, "package polycore\n").unwrap();
        writeln!(
            out,
            "import (\n\t\"bytes\"\n\t\"crypto/sha256\"\n\t\"encoding/hex\"\n\t\"encoding/json\"\n\t\"errors\"\n\t\"fmt\"\n\t\"os\"\n\t\"os/exec\"\n\t\"path/filepath\"\n\t\"runtime\"\n\t\"strings\"\n\t\"sync\"\n)\n"
        )
        .unwrap();
        writeln!(out, "const Binary = {:?}\n", ir.binary).unwrap();
        writeln!(
            out,
            "// ByteArray marshals/unmarshals as a JSON number array `[0, 1, 255]` to match Rust `Vec<u8>`\n// (Go's default `[]byte` uses base64 strings).\ntype ByteArray []byte\n\nfunc (b ByteArray) MarshalJSON() ([]byte, error) {{\n\tif b == nil {{\n\t\treturn []byte(\"[]\"), nil\n\t}}\n\tnums := make([]uint16, len(b))\n\tfor i, v := range b {{\n\t\tnums[i] = uint16(v)\n\t}}\n\treturn json.Marshal(nums)\n}}\n\nfunc (b *ByteArray) UnmarshalJSON(data []byte) error {{\n\tvar nums []uint16\n\tif err := json.Unmarshal(data, &nums); err != nil {{\n\t\treturn err\n\t}}\n\tout := make(ByteArray, len(nums))\n\tfor i, v := range nums {{\n\t\tif v > 255 {{\n\t\t\treturn fmt.Errorf(\"byte value %d out of range\", v)\n\t\t}}\n\t\tout[i] = byte(v)\n\t}}\n\t*b = out\n\treturn nil\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "// bundledExecutable is populated by bundled_<os>_<arch>.go when packaged via `//go:embed`.\nvar (\n\tbundledExecutable []byte\n\textractOnce       sync.Once\n\textractedPath     string\n\textractErr        error\n)\n"
        )
        .unwrap();
        writeln!(
            out,
            "type WireError struct {{\n\tCode    string `json:\"code\"`\n\tMessage string `json:\"message\"`\n}}\n\nfunc (e *WireError) Error() string {{\n\treturn fmt.Sprintf(\"%s: %s\", e.Code, e.Message)\n}}\n"
        )
        .unwrap();

        for ty in &ir.types {
            writeln!(out, "// {}", sanitize_line_doc(&ty.doc)).unwrap();
            writeln!(out, "type {} struct {{", ty.name).unwrap();
            for field in &ty.fields {
                let parsed = parse_lattice("go", &field.ty)?;
                let go_name = to_pascal(&field.name);
                writeln!(
                    out,
                    "\t{go_name} {} `json:\"{}\"`",
                    map_go_type(&parsed),
                    field.name
                )
                .unwrap();
            }
            writeln!(out, "}}\n").unwrap();
        }

        writeln!(
            out,
            "func exeName() string {{\n\tif runtime.GOOS == \"windows\" {{\n\t\treturn Binary + \".exe\"\n\t}}\n\treturn Binary\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "func resolveBin(overrideBin string) (string, error) {{\n\tif overrideBin != \"\" {{\n\t\treturn overrideBin, nil\n\t}}\n\tif env := os.Getenv({ENV_BIN_VAR:?}); env != \"\" {{\n\t\treturn env, nil\n\t}}\n\tif len(bundledExecutable) > 0 {{\n\t\textractOnce.Do(func() {{\n\t\t\tsum := sha256.Sum256(bundledExecutable)\n\t\t\tbase, err := os.UserCacheDir()\n\t\t\tif err != nil {{\n\t\t\t\tbase = os.TempDir()\n\t\t\t}}\n\t\t\tdir := filepath.Join(base, \"poly-core\", hex.EncodeToString(sum[:8]))\n\t\t\tif err := os.MkdirAll(dir, 0o755); err != nil {{\n\t\t\t\textractErr = err\n\t\t\t\treturn\n\t\t\t}}\n\t\t\ttarget := filepath.Join(dir, exeName())\n\t\t\tif _, err := os.Stat(target); err == nil {{\n\t\t\t\textractedPath = target\n\t\t\t\treturn\n\t\t\t}}\n\t\t\ttmp, err := os.CreateTemp(dir, \"polyc-*\")\n\t\t\tif err != nil {{\n\t\t\t\textractErr = err\n\t\t\t\treturn\n\t\t\t}}\n\t\t\ttmpPath := tmp.Name()\n\t\t\tif _, err := tmp.Write(bundledExecutable); err != nil {{\n\t\t\t\t_ = tmp.Close()\n\t\t\t\t_ = os.Remove(tmpPath)\n\t\t\t\textractErr = err\n\t\t\t\treturn\n\t\t\t}}\n\t\t\t_ = tmp.Close()\n\t\t\t_ = os.Chmod(tmpPath, 0o755)\n\t\t\tif err := os.Rename(tmpPath, target); err != nil {{\n\t\t\t\t_ = os.Remove(tmpPath)\n\t\t\t\tif _, statErr := os.Stat(target); statErr != nil {{\n\t\t\t\t\textractErr = err\n\t\t\t\t\treturn\n\t\t\t\t}}\n\t\t\t}}\n\t\t\textractedPath = target\n\t\t}})\n\t\tif extractErr != nil {{\n\t\t\treturn \"\", extractErr\n\t\t}}\n\t\treturn extractedPath, nil\n\t}}\n\treturn exeName(), nil\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "func callPort[Req any, Resp any](port string, req Req, overrideBin string) (Resp, error) {{\n\tvar zero Resp\n\texe, err := resolveBin(overrideBin)\n\tif err != nil {{\n\t\treturn zero, err\n\t}}\n\tpayload, err := json.Marshal(req)\n\tif err != nil {{\n\t\treturn zero, err\n\t}}\n\tcmd := exec.Command(exe, \"call\", port, \"--json\")\n\tcmd.Stdin = bytes.NewReader(payload)\n\tvar stdout, stderr bytes.Buffer\n\tcmd.Stdout = &stdout\n\tcmd.Stderr = &stderr\n\trunErr := cmd.Run()\n\traw := strings.TrimSpace(stdout.String())\n\tif raw == \"\" {{\n\t\tif runErr != nil {{\n\t\t\tvar exitErr *exec.ExitError\n\t\t\tif !errors.As(runErr, &exitErr) {{\n\t\t\t\treturn zero, fmt.Errorf(\"failed to exec %s: %w\", exe, runErr)\n\t\t\t}}\n\t\t}}\n\t\treturn zero, fmt.Errorf(\"%s failed: %s\", Binary, strings.TrimSpace(stderr.String()))\n\t}}\n\tvar env struct {{\n\t\tStatus string          `json:\"status\"`\n\t\tValue  json.RawMessage `json:\"value\"`\n\t\tError  *WireError      `json:\"error\"`\n\t}}\n\tif err := json.Unmarshal([]byte(raw), &env); err != nil {{\n\t\treturn zero, fmt.Errorf(\"%s emitted non-JSON output: %w (stderr: %s)\", Binary, err, strings.TrimSpace(stderr.String()))\n\t}}\n\tswitch env.Status {{\n\tcase \"ok\":\n\t\tvar resp Resp\n\t\tif err := json.Unmarshal(env.Value, &resp); err != nil {{\n\t\t\treturn zero, err\n\t\t}}\n\t\treturn resp, nil\n\tcase \"err\":\n\t\tif env.Error == nil {{\n\t\t\treturn zero, fmt.Errorf(\"%s returned err status without error payload\", Binary)\n\t\t}}\n\t\treturn zero, env.Error\n\tdefault:\n\t\treturn zero, fmt.Errorf(\"%s returned invalid envelope status %q\", Binary, env.Status)\n\t}}\n}}\n"
        )
        .unwrap();

        for port in &ir.ports {
            let fn_name = to_pascal(&port.name);
            writeln!(out, "// {}", sanitize_line_doc(&port.doc)).unwrap();
            writeln!(
                out,
                "func {fn_name}(req {}, overrideBin string) ({}, error) {{\n\treturn callPort[{}, {}]({:?}, req, overrideBin)\n}}\n",
                port.input, port.output, port.input, port.output, port.name
            )
            .unwrap();
        }

        Ok(vec![GeneratedFile {
            path: "dist/go/generated.go".to_owned(),
            content: out,
        }])
    }
}

fn map_go_type(ty: &LatticeType) -> String {
    match ty {
        LatticeType::Bool => "bool".to_owned(),
        LatticeType::I8 => "int8".to_owned(),
        LatticeType::I16 => "int16".to_owned(),
        LatticeType::I32 => "int32".to_owned(),
        LatticeType::U8 => "uint8".to_owned(),
        LatticeType::U16 => "uint16".to_owned(),
        LatticeType::U32 => "uint32".to_owned(),
        LatticeType::F32 => "float32".to_owned(),
        LatticeType::F64 => "float64".to_owned(),
        LatticeType::String => "string".to_owned(),
        LatticeType::Bytes => "ByteArray".to_owned(),
        LatticeType::Option(inner) => format!("*{}", map_go_type(inner)),
        LatticeType::Vec(inner) => format!("[]{}", map_go_type(inner)),
        LatticeType::Map(val) => format!("map[string]{}", map_go_type(val)),
        LatticeType::Named(name) => name.clone(),
    }
}
