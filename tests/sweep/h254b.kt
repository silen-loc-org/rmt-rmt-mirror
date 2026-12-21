class Counter {
    private var count = 0
    fun incrementer(step: Int): () -> Int = {
        count += step
        count
    }
}

fun makeAccumulators(): List<() -> Int> {
    val fns = mutableListOf<() -> Int>()
    var shared = 0
    for (i in 1..3) {
        var local = i * 10
        fns += {
            local++
            shared += i
            local + shared
        }
    }
    fns += { shared * 100 }
    return fns
}

fun outerNest(): String {
    var depth = 0
    val log = StringBuilder()
    fun enter(tag: String) {
        depth++
        log.append("[").append(tag).append(depth).append("]")
    }
    fun leave() {
        depth--
    }
    val actions = listOf("a", "b", "c").map { name ->
        { x: Int ->
            enter(name)
            var acc = x
            listOf(1, 2).forEach { k ->
                run {
                    acc += k * depth
                    log.append(acc).append(';')
                }
            }
            leave()
            acc
        }
    }
    val results = actions.mapIndexed { i, f -> f(i + 1) }
    log.append("results=").append(results)
    return log.toString()
}

fun localClassDemo(base: Int): List<String> {
    var bumps = 0
    open class Shape(val label: String) {
        open fun area(): Int = base
    }
    class Square(val side: Int) : Shape("sq$side") {
        override fun area(): Int {
            bumps++
            return side * side + base
        }
    }
    val shapes = (1..3).map { Square(it) }
    val described = shapes.map { "${it.label}=${it.area()}" }
    return described + "bumps=$bumps"
}

fun retryWithState(limit: Int): String {
    var attempts = 0
    var lastErr: String? = null
    fun attempt(n: Int): Int? {
        attempts++
        if (n % 3 != 2) {
            lastErr = "fail@$n"
            return null
        }
        return n * 7
    }
    var result: Int? = null
    var n = 0
    while (n < limit && result == null) {
        result = attempt(n)
        n++
    }
    return "result=$result attempts=$attempts last=$lastErr"
}

fun lambdaChain(): List<String> {
    val events = mutableListOf<String>()
    var level = 0
    val push: (String) -> Unit = { s ->
        events += "${"-".repeat(level)}$s"
    }
    val nest: ((() -> Unit) -> Unit) = { body ->
        level++
        body()
        level--
    }
    nest {
        push("outer")
        nest {
            push("middle")
            nest {
                push("inner")
                level += 10
            }
            push("back-middle level=$level")
        }
        push("back-outer level=$level")
    }
    push("top level=$level")
    return events
}

fun main() {
    val c = Counter()
    val inc = c.incrementer(3)
    val dec = c.incrementer(-1)
    println(listOf(inc(), inc(), dec(), inc()))

    val accs = makeAccumulators()
    println(accs.map { it() })
    println(accs.map { it() })

    println(outerNest())
    println(localClassDemo(4))
    println(retryWithState(10))
    println(retryWithState(2))
    lambdaChain().forEach { println(it) }

    var total = 0
    val adders = (1..4).map { k ->
        { v: Int ->
            total += v * k
            total
        }
    }
    println(adders.map { it(1) })
    println("total=$total")

    val squares = generateSequence(1) { it + 1 }
        .take(6)
        .map { n -> { m: Int -> n * m } }
        .toList()
    println(squares.map { f -> f(3) + f(4) })
}
