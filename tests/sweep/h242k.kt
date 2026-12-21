fun describe(x: Any): String = when (x) {
    is Int -> when (x) {
        in Int.MIN_VALUE..-1 -> "negative int"
        0 -> "zero"
        in 1..9 -> "digit"
        else -> "big int"
    }
    is String -> if (x.isEmpty()) "empty string" else "string of ${x.length}"
    is List<*> -> "list size ${x.size}"
    is Pair<*, *> -> "pair starting with ${x.first}"
    else -> "unknown ${x.javaClass.simpleName}"
}

fun adder(a: Int): (Int) -> (Int) -> Int = { b -> { c -> a + b + c } }

fun compose(vararg fs: (Int) -> Int): (Int) -> Int {
    var result: (Int) -> Int = { it }
    for (f in fs) {
        val prev = result
        result = { x -> f(prev(x)) }
    }
    return result
}

fun makeCounter(step: Int): () -> Int {
    var n = 0
    return {
        n += step
        n
    }
}

val operators: Map<String, (Int) -> (Int) -> Int> = mapOf(
    "add" to { a: Int -> { b: Int -> a + b } },
    "sub" to { a: Int -> { b: Int -> a - b } },
    "pow" to { a: Int -> { b: Int -> pow(a, b) } }
)

fun pow(base: Int, exp: Int): Int {
    var r = 1
    repeat(exp) { r *= base }
    return r
}

fun pipeline(stages: List<(String) -> String>): (String) -> String = { input ->
    stages.fold(input) { acc, stage -> stage(acc) }
}

fun main() {
    val samples: List<Any> = listOf(-4, 0, 7, 42, "", "rmt", listOf(1, 2), Pair("k", 1), 2.5)
    for (s in samples) println(describe(s))

    println(adder(1)(2)(3))
    val add10 = adder(10)
    println(add10(5)(5))
    println(compose({ it + 1 }, { it * 3 }, { it - 2 })(4))

    val counter = makeCounter(5)
    println(listOf(counter(), counter(), counter()))
    val other = makeCounter(1)
    println("${other()} ${counter()}")

    for (name in listOf("add", "sub", "pow")) {
        val op = operators[name]!!
        println("$name: ${op(2)(5)}")
    }

    val shout = pipeline(listOf<(String) -> String>({ it.trim() }, { it.uppercase() }, { "$it!" }))
    println(shout("  hello  "))

    val handlers = listOf<(Int) -> String>({ "even" }, { "odd" })
    println((1..4).map { handlers[it % 2](it) })
}
