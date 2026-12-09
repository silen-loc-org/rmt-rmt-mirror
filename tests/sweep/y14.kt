// Function types: stored lambdas, composition, lambda with receiver, and returning functions.
typealias IntOp = (Int) -> Int

fun compose(f: IntOp, g: IntOp): IntOp = { x -> g(f(x)) }

fun makeAdder(k: Int): IntOp = { it + k }

fun applyTwice(f: IntOp, x: Int): Int = f(f(x))

class Pipeline {
    private val steps = mutableListOf<IntOp>()
    fun step(f: IntOp): Pipeline {
        steps += f
        return this
    }
    fun run(x: Int): Int = steps.fold(x) { acc, f -> f(acc) }
}

fun buildString(block: StringBuilder.() -> Unit): String {
    val sb = StringBuilder()
    sb.block()
    return sb.toString()
}

fun Int.times3(): Int = this * 3

fun main() {
    val inc = makeAdder(1)
    val dbl: IntOp = { it * 2 }
    println(compose(inc, dbl)(5))
    println(compose(dbl, inc)(5))
    println(applyTwice(dbl, 3))
    println(applyTwice(::makeAdder.let { { x: Int -> x - 1 } }, 10))
    val p = Pipeline().step(inc).step(dbl).step { it - 3 }
    println(p.run(4))
    println(listOf(1, 2, 3).map(dbl).map(makeAdder(10)))
    val ref: (Int) -> Int = Int::times3
    println(ref(7))
    val text = buildString {
        append("a")
        append(length)
        append("b")
    }
    println(text)
    val ops: Map<String, (Double, Double) -> Double> = mapOf(
        "add" to { a, b -> a + b },
        "pow" to { a, b -> Math.pow(a, b) },
    )
    for ((name, op) in ops) println("$name ${op(2.0, 5.0)}")
    val nullableFn: ((String) -> Int)? = null
    println(nullableFn?.invoke("abc") ?: "no fn")
    var counter = 0
    val tick: () -> Int = { counter++; counter }
    tick()
    tick()
    println(counter)
}
