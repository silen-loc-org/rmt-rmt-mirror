fun applyTwice(f: (Int) -> Int, x: Int): Int = f(f(x))

fun compose(f: (Int) -> Int, g: (Int) -> Int): (Int) -> Int = { x -> f(g(x)) }

fun makeCounter(start: Int, step: Int): () -> Int {
    var current = start
    return {
        val result = current
        current += step
        result
    }
}

fun twice(x: Int): Int = x * 2

fun inc(x: Int): Int = x + 1

fun runAll(actions: List<() -> Unit>) {
    for (a in actions) a()
}

class Pipeline<T>(private val steps: MutableList<(T) -> T> = mutableListOf()) {
    fun add(step: (T) -> T): Pipeline<T> {
        steps.add(step)
        return this
    }

    fun run(input: T): T {
        var value = input
        for (s in steps) value = s(value)
        return value
    }
}

fun main() {
    var total = 0
    val addToTotal: (Int) -> Unit = { total += it }
    listOf(1, 2, 3).forEach(addToTotal)
    println("total=$total")

    val pipeline = compose(::twice, ::inc)
    println(pipeline(5))
    println(applyTwice(::twice, 3))
    println(applyTwice({ it - 1 }, 10))

    val counter = makeCounter(10, 5)
    println(counter() to counter() to counter())

    var log = ""
    val actions = listOf<() -> Unit>(
        { log += "a" },
        { log += "b" },
        { log += "c$total" }
    )
    runAll(actions)
    runAll(actions)
    println(log)

    val p = Pipeline<String>().add { it.trim() }.add { it.uppercase() }.add { "[$it]" }
    println(p.run("  hello  "))

    val numbers = (1..6).map { it * it }
    println(numbers.filter { it % 2 == 0 }.reduce { acc, x -> acc + x })
    val fns: List<(Int) -> Int> = listOf(::twice, ::inc, { it * 10 })
    println(fns.fold(1) { acc, f -> f(acc) })
    val sumWith = fun(a: Int, b: Int): Int = a + b
    println(sumWith(3, 4))
    println(numbers.map(::inc).joinToString())
}
