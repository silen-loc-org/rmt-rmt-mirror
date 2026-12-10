// Higher-order functions: function types, composition, currying, inline functions, and lambda sinks.
typealias Pred = (Int) -> Boolean
typealias Transform = (Int) -> Int

fun compose(vararg fs: Transform): Transform = { x ->
    var v = x
    for (f in fs) v = f(v)
    v
}

fun andAll(vararg ps: Pred): Pred = { x -> ps.all { it(x) } }

fun curriedAdd(a: Int): (Int) -> (Int) -> Int = { b -> { c -> a + b * c } }

inline fun repeatIf(n: Int, cond: (Int) -> Boolean, body: (Int) -> Unit): Int {
    var done = 0
    for (i in 0 until n) {
        if (cond(i)) {
            body(i)
            done++
        }
    }
    return done
}

inline fun <T> measure(label: String, block: () -> T): T {
    val result = block()
    println("measured $label")
    return result
}

fun runLater(task: () -> String, sink: (String) -> Unit) {
    sink(task())
}

inline fun withLogger(log: (String) -> Unit, action: () -> String) {
    log("start")
    log(action())
}

fun main() {
    val inc: Transform = { it + 1 }
    val dbl: Transform = { it * 2 }
    println(compose(inc, dbl, inc)(5))
    println(compose()(7))
    val even: Pred = { it % 2 == 0 }
    val big: Pred = { it > 10 }
    val both = andAll(even, big)
    println((8..14).filter(both))
    println(curriedAdd(1)(2)(3))
    val seen = mutableListOf<Int>()
    val n = repeatIf(10, { it % 3 == 0 }) { seen.add(it) }
    println("$n $seen")
    val total = measure("sum") { (1..100).sum() }
    println(total)
    var captured = 0
    runLater({ "value ${++captured}" }) { println(it) }
    println(captured)
    withLogger({ println(it) }) { "abc".uppercase() }
    val fns = listOf<(Int) -> Int>({ it * it }, { -it }, inc)
    println(fns.map { it(4) })
    println(fns.fold(3) { acc, f -> f(acc) })
    val ops = mapOf<String, (Int, Int) -> Int>("+" to { a, b -> a + b }, "max" to { a, b -> maxOf(a, b) })
    println(ops["max"]?.invoke(3, 9))
    println(ops.getValue("+")(2, 2))
}
