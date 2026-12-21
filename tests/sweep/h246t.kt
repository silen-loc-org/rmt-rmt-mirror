sealed interface Cmd {
    data class Push(val v: Int) : Cmd
    data object Add : Cmd
    data class Store(val name: String) : Cmd
    data class Load(val name: String) : Cmd
    data class Jump(val target: Int, val ifZero: Boolean = false) : Cmd
    data object Print : Cmd
}

class VmError(msg: String) : RuntimeException(msg)

class Vm(private val program: List<Cmd>) {
    private val stack = ArrayList<Int>()
    private val vars = HashMap<String, Int>()
    private val out = StringBuilder()

    var steps = 0
        private set

    fun run(maxSteps: Int = 100): String {
        var pc = 0
        while (pc < program.size) {
            if (++steps > maxSteps) throw VmError("step limit at pc=$pc")
            val cmd = program[pc]
            pc = when (cmd) {
                is Cmd.Push -> {
                    stack += cmd.v
                    pc + 1
                }
                Cmd.Add -> {
                    val b = pop()
                    val a = pop()
                    stack += a + b
                    pc + 1
                }
                is Cmd.Store -> {
                    vars[cmd.name] = pop()
                    pc + 1
                }
                is Cmd.Load -> {
                    stack += vars[cmd.name] ?: throw VmError("unset ${cmd.name}")
                    pc + 1
                }
                is Cmd.Jump -> {
                    val top = if (cmd.ifZero) stack.removeLast() else null
                    if (!cmd.ifZero || top == 0) cmd.target else pc + 1
                }
                Cmd.Print -> {
                    out.append(stack.lastOrNull() ?: "-").append(';')
                    pc + 1
                }
            }
        }
        return out.toString()
    }

    private fun pop(): Int = if (stack.isEmpty()) throw VmError("stack underflow") else stack.removeLast()
}

fun parse(line: String): Cmd {
    val parts = line.trim().split(Regex("\\s+"))
    return when (parts[0].uppercase()) {
        "PUSH" -> Cmd.Push(parts[1].toInt())
        "ADD" -> Cmd.Add
        "STORE" -> Cmd.Store(parts[1])
        "LOAD" -> Cmd.Load(parts[1])
        "JZ" -> Cmd.Jump(parts[1].toInt(), ifZero = true)
        "JMP" -> Cmd.Jump(parts[1].toInt())
        "PRINT" -> Cmd.Print
        else -> throw VmError("bad op '${parts[0]}'")
    }
}

fun main() {
    val src = listOf("push 2", "push 3", "add", "print", "store x", "load x", "load x", "add", "print")
    val prog = src.map(::parse)
    println(prog.take(3))
    println(prog[4])
    val vm = Vm(prog)
    println(vm.run())
    println(vm.steps)

    val loop = listOf("push 0", "jz 3", "print", "push 5", "print")
    println(Vm(loop.map(::parse)).run())
    println(runCatching { Vm(listOf(Cmd.Add)).run() }.exceptionOrNull()?.message)
    println(runCatching { Vm(listOf(Cmd.Jump(0))).run(10) }.exceptionOrNull()?.message)
    println(runCatching { parse("mul 2") }.exceptionOrNull()?.message)
    println(runCatching { Vm(listOf(Cmd.Load("q"))).run() }.exceptionOrNull()?.message)
    println("${Cmd.Push(4) == Cmd.Push(4)} ${Cmd.Add == Cmd.Add}")
    println(Cmd.Jump(7).copy(ifZero = true))
    println(Cmd.Print.toString())
    val counts = prog.groupingBy { it::class.simpleName }.eachCount()
    println(counts)
}
