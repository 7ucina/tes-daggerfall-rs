// Give every function Watcom's register convention, then export the function
// list and the decompiled C of every function.
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.database.SpecExtension;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.SourceType;
import java.io.*;

public class DfPost extends GhidraScript {
    static final String WATCALL =
        "<prototype name=\"__watcall\" extrapop=\"unknown\" stackshift=\"4\">" +
        "<input><pentry minsize=\"1\" maxsize=\"4\"><register name=\"EAX\"/></pentry>" +
        "<pentry minsize=\"1\" maxsize=\"4\"><register name=\"EDX\"/></pentry>" +
        "<pentry minsize=\"1\" maxsize=\"4\"><register name=\"EBX\"/></pentry>" +
        "<pentry minsize=\"1\" maxsize=\"4\"><register name=\"ECX\"/></pentry>" +
        "<pentry minsize=\"1\" maxsize=\"500\" align=\"4\"><addr offset=\"4\" space=\"stack\"/></pentry></input>" +
        "<output><pentry minsize=\"1\" maxsize=\"4\"><register name=\"EAX\"/></pentry>" +
        "<pentry minsize=\"5\" maxsize=\"8\"><addr space=\"join\" piece1=\"EDX\" piece2=\"EAX\"/></pentry></output>" +
        "<unaffected><register name=\"EBX\"/><register name=\"ECX\"/><register name=\"EDX\"/>" +
        "<register name=\"ESI\"/><register name=\"EDI\"/><register name=\"EBP\"/><register name=\"ESP\"/>" +
        "<register name=\"DF\"/></unaffected></prototype>";

    public void run() throws Exception {
        new SpecExtension(currentProgram).addReplaceCompilerSpecExtension(WATCALL, monitor);
        String out = getScriptArgs()[0];
        FunctionIterator it = currentProgram.getFunctionManager().getFunctions(true);
        PrintWriter list = new PrintWriter(new FileWriter(out + "/functions.tsv"));
        int n = 0;
        while (it.hasNext()) {
            Function f = it.next();
            f.setCallingConvention("__watcall");
            list.printf("%08x\t%d\t%s%n", f.getEntryPoint().getOffset(), f.getBody().getNumAddresses(), f.getName());
            n++;
        }
        list.close();
        println("functions: " + n);
        DecompInterface d = new DecompInterface();
        d.openProgram(currentProgram);
        PrintWriter c = new PrintWriter(new FileWriter(out + "/fall.c"));
        it = currentProgram.getFunctionManager().getFunctions(true);
        while (it.hasNext() && !monitor.isCancelled()) {
            Function f = it.next();
            DecompileResults r = d.decompileFunction(f, 60, monitor);
            c.printf("// %08x %s%n", f.getEntryPoint().getOffset(), f.getName());
            if (r.decompileCompleted()) c.println(r.getDecompiledFunction().getC());
            else c.println("// decompile failed: " + r.getErrorMessage());
        }
        c.close();
    }
}
