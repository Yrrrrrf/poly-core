//! Zero-dependency Go subprocess shim emitter (`//go:embed` bundled binary extraction included).

use std::fmt::Write as _;

use poly_core_ir::{IrManifest, LatticeType};

use crate::emit::common::{ENV_BIN_VAR, GENERATED_NOTICE, parse_lattice, to_pascal};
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
            "import (\n\t\"bytes\"\n\t\"encoding/json\"\n\t\"errors\"\n\t\"fmt\"\n\t\"os\"\n\t\"os/exec\"\n\t\"path/filepath\"\n\t\"strings\"\n\t\"sync\"\n)\n"
        )
        .unwrap();
        writeln!(out, "const Binary = {:?}\n", ir.binary).unwrap();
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
            writeln!(out, "// {}", ty.doc).unwrap();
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
            "func resolveBin(overrideBin string) (string, error) {{\n\tif overrideBin != \"\" {{\n\t\treturn overrideBin, nil\n\t}}\n\tif env := os.Getenv({ENV_BIN_VAR:?}); env != \"\" {{\n\t\treturn env, nil\n\t}}\n\tif len(bundledExecutable) > 0 {{\n\t\textractOnce.Do(func() {{\n\t\t\tdir, err := os.MkdirTemp(\"\", \"poly-core-*\")\n\t\t\tif err != nil {{\n\t\t\t\textractErr = err\n\t\t\t\treturn\n\t\t\t}}\n\t\t\tp := filepath.Join(dir, Binary)\n\t\t\tif err := os.WriteFile(p, bundledExecutable, 0o755); err != nil {{\n\t\t\t\textractErr = err\n\t\t\t\treturn\n\t\t\t}}\n\t\t\textractedPath = p\n\t\t}})\n\t\tif extractErr != nil {{\n\t\t\treturn \"\", extractErr\n\t\t}}\n\t\treturn extractedPath, nil\n\t}}\n\treturn Binary, nil\n}}\n"
        )
        .unwrap();
        writeln!(
            out,
            "func callPort[Req any, Resp any](port string, req Req, overrideBin string) (Resp, error) {{\n\tvar zero Resp\n\texe, err := resolveBin(overrideBin)\n\tif err != nil {{\n\t\treturn zero, err\n\t}}\n\tpayload, err := json.Marshal(req)\n\tif err != nil {{\n\t\treturn zero, err\n\t}}\n\tcmd := exec.Command(exe, \"call\", port, \"--json\")\n\tcmd.Stdin = bytes.NewReader(payload)\n\tvar stdout, stderr bytes.Buffer\n\tcmd.Stdout = &stdout\n\tcmd.Stderr = &stderr\n\trunErr := cmd.Run()\n\traw := strings.TrimSpace(stdout.String())\n\tif raw == \"\" {{\n\t\tif runErr != nil {{\n\t\t\tvar exitErr *exec.ExitError\n\t\t\tif !errors.As(runErr, &exitErr) {{\n\t\t\t\treturn zero, fmt.Errorf(\"failed to exec %s: %w\", exe, runErr)\n\t\t\t}}\n\t\t}}\n\t\treturn zero, fmt.Errorf(\"%s failed: %s\", Binary, strings.TrimSpace(stderr.String()))\n\t}}\n\tvar env struct {{\n\t\tStatus string          `json:\"status\"`\n\t\tValue  json.RawMessage `json:\"value\"`\n\t\tError  *WireError      `json:\"error\"`\n\t}}\n\tif err := json.Unmarshal([]byte(raw), &env); err != nil {{\n\t\treturn zero, err\n\t}}\n\tswitch env.Status {{\n\tcase \"ok\":\n\t\tvar resp Resp\n\t\tif err := json.Unmarshal(env.Value, &resp); err != nil {{\n\t\t\treturn zero, err\n\t\t}}\n\t\treturn resp, nil\n\tcase \"err\":\n\t\tif env.Error == nil {{\n\t\t\treturn zero, fmt.Errorf(\"%s returned err status without error payload\", Binary)\n\t\t}}\n\t\treturn zero, env.Error\n\tdefault:\n\t\treturn zero, fmt.Errorf(\"%s returned invalid envelope status %q\", Binary, env.Status)\n\t}}\n}}\n"
        )
        .unwrap();

        for port in &ir.ports {
            let fn_name = to_pascal(&port.name);
            writeln!(out, "// {}", port.doc).unwrap();
            writeln!(
                out,
                "func {fn_name}(req {}, overrideBin string) ({}, error) {{\n\treturn callPort[{}, {}]({:?}, req, overrideBin)\n}}",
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
        LatticeType::Bytes => "[]byte".to_owned(),
        LatticeType::Option(inner) => format!("*{}", map_go_type(inner)),
        LatticeType::Vec(inner) => format!("[]{}", map_go_type(inner)),
        LatticeType::Map(val) => format!("map[string]{}", map_go_type(val)),
        LatticeType::Named(name) => name.clone(),
    }
}
