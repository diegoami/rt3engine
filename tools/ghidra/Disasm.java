import ghidra.app.script.GhidraScript;
import ghidra.program.model.listing.*;
import ghidra.program.model.address.*;

/** Prints the instructions from a start address for a count: Disasm.java <addr> <count>. */
public class Disasm extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        Address a = toAddr(args[0]);
        int n = Integer.parseInt(args[1]);
        Listing l = currentProgram.getListing();
        for (int i = 0; i < n; i++) {
            Instruction ins = l.getInstructionAt(a);
            if (ins == null) { a = a.next(); continue; }
            println(ins.getAddress() + "  " + ins);
            a = ins.getNext() == null ? a.next() : ins.getNext().getAddress();
        }
    }
}
