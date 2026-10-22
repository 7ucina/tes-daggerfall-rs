// Split the flat image into FALL.EXE's three LE objects: game C code, XnGine (asm), DGROUP.
import ghidra.app.script.GhidraScript;
import ghidra.program.model.mem.*;
import ghidra.program.model.address.*;

public class DfPre extends GhidraScript {
    public void run() throws Exception {
        Memory mem = currentProgram.getMemory();
        AddressSpace sp = currentProgram.getAddressFactory().getDefaultAddressSpace();
        MemoryBlock b = mem.getBlock(sp.getAddress(0x10000));
        mem.split(b, sp.getAddress(0xc0000));
        mem.split(mem.getBlock(sp.getAddress(0xc0000)), sp.getAddress(0x170000));
        String[] names = {"game", "xngine", "dgroup"};
        long[] bases = {0x10000, 0xc0000, 0x170000};
        for (int i = 0; i < 3; i++) {
            MemoryBlock m = mem.getBlock(sp.getAddress(bases[i]));
            m.setName(names[i]);
            m.setExecute(i != 2);  // object 2 is XnGine: assembly code and data interleaved
            m.setWrite(i != 0);
        }
        Address entry = sp.getAddress(0x9deb4);
        currentProgram.getSymbolTable().addExternalEntryPoint(entry);
        createFunction(entry, "_cstart_");
        disassemble(entry);
    }
}
