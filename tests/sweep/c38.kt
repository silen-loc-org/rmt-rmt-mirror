// Stack-based bytecode interpreter for a tiny language: an enum opcode with fields, a when over it, and a Deque stack.
import java.util.ArrayDeque

enum class Op(val arity: Int) {
    PUSH(1), ADD(0), SUB(0), MUL(0), DUP(0), SWAP(0), JZ(1), JMP(1), PRINT(0), HALT(0);

    companion object {
        fun parse(word: String): Op? = entries.firstOrNull { it.name == word.uppercase() }
    }
}

class Instr(val op: Op, val arg: Int = 0) {
    override fun toString(): String = if (op.arity == 0) op.name else "${op.name} $arg"
}

class Vm(private val code: List<Instr>) {
    private val stack = ArrayDeque<Int>()
    private val out = StringBuilder()
    var steps = 0
        private set

    private fun pop(): Int = stack.removeLast()

    fun run(limit: Int = 200): String {
        var pc = 0
        loop@ while (pc < code.size) {
            if (++steps > limit) {
                out.append("limit")
                break
            }
            val ins = code[pc]
            pc++
            when (ins.op) {
                Op.PUSH -> stack.addLast(ins.arg)
                Op.ADD -> stack.addLast(pop() + pop())
                Op.SUB -> {
                    val b = pop()
                    val a = pop()
                    stack.addLast(a - b)
                }
                Op.MUL -> stack.addLast(pop() * pop())
                Op.DUP -> {
                    val top = stack.peekLast()
                    stack.addLast(top)
                }
                Op.SWAP -> {
                    val a = pop()
                    val b = pop()
                    stack.addLast(a)
                    stack.addLast(b)
                }
                Op.JZ -> if (pop() == 0) pc = ins.arg
                Op.JMP -> pc = ins.arg
                Op.PRINT -> out.append(stack.peekLast()).append(' ')
                Op.HALT -> break@loop
            }
        }
        return out.toString().trim()
    }
}

fun assemble(src: String): List<Instr> = src.lines().map { it.trim() }.filter { it.isNotEmpty() && !it.startsWith("#") }.map { line ->
    val parts = line.split(' ')
    val op = Op.parse(parts[0]) ?: throw IllegalArgumentException("unknown op ${parts[0]}")
    Instr(op, if (op.arity == 1) parts[1].toInt() else 0)
}

fun main() {
    val prog = assemble(
        """
        # countdown from 3, printing each value
        push 3
        print
        push 1
        sub
        dup
        jz 7
        jmp 1
        halt
        """.trimIndent(),
    )
    println(prog)
    val vm = Vm(prog)
    println("output: " + vm.run())
    println("steps=${vm.steps}")

    val arith = assemble("push 6\npush 7\nmul\nprint\npush 2\nswap\nsub\nprint")
    println(Vm(arith).run())
    println(Vm(assemble("push 1\njmp 0")).run(limit = 10))
    println(runCatching { assemble("frob 2") }.exceptionOrNull()?.message)
    println(Op.parse("halt")?.arity)
    println(Op.entries.count { it.arity == 1 })
    println(Instr(Op.PUSH, 9))
    println(Instr(Op.DUP))
    println(Vm(listOf(Instr(Op.PUSH, 4), Instr(Op.DUP), Instr(Op.MUL), Instr(Op.PRINT))).run())
}
