class Session {
    lateinit var user: String
    lateinit var token: StringBuilder

    fun status(): String {
        val u = if (this::user.isInitialized) "user=$user" else "no user"
        val t = if (this::token.isInitialized) "token=${token.length}" else "no token"
        return "$u $t"
    }

    fun login(name: String) {
        user = name
        token = StringBuilder(name.reversed())
    }
}

fun primesUpTo(limit: Int): Sequence<Int> = sequence {
    var n = 2
    while (n <= limit) {
        var isPrime = true
        var d = 2
        while (d * d <= n) {
            if (n % d == 0) {
                isPrime = false
                break
            }
            d++
        }
        if (isPrime) yield(n)
        n++
    }
}

fun fibs(): Sequence<Long> = sequence {
    var a = 0L
    var b = 1L
    while (true) {
        yield(a)
        val t = a + b
        a = b
        b = t
    }
}

fun gridSearch(rows: Int, cols: Int, target: Int): Pair<Int, Int>? {
    var found: Pair<Int, Int>? = null
    outer@ for (r in 0 until rows) {
        for (c in 0 until cols) {
            if (r * cols + c == target) {
                found = r to c
                break@outer
            }
        }
    }
    return found
}

fun collatzSteps(start: Long): Int {
    var n = start
    var steps = 0
    do {
        n = if (n % 2 == 0L) n / 2 else 3 * n + 1
        steps++
    } while (n != 1L)
    return steps
}

fun main() {
    val s = Session()
    println(s.status())
    s.login("bob")
    println(s.status())

    println(primesUpTo(40).toList())
    println(fibs().take(12).toList())
    println(fibs().filter { it % 2 == 0L }.take(5).toList())
    println(fibs().map { it * it }.takeWhile { it < 500 }.count())
    val gen = sequence {
        yield("a")
        yield("b")
    }
    println(gen.toList() + gen.toList())

    println(gridSearch(3, 4, 6))
    println(gridSearch(2, 2, 9))

    var i = 0
    var hits = 0
    loop@ while (true) {
        i++
        when {
            i % 5 == 0 -> continue@loop
            i > 17 -> break@loop
        }
        hits += i
    }
    println("i=$i hits=$hits")

    var k = 10
    do {
        k -= 3
    } while (k > 0)
    println("k=$k")

    var attempts = 0
    run retry@{
        repeat(5) { round ->
            attempts++
            if (round == 2) return@retry
        }
    }
    println("attempts=$attempts")

    val lazyCalls = intArrayOf(0)
    val value by lazy {
        lazyCalls[0]++
        "computed"
    }
    println("before")
    println(value + value)
    println(lazyCalls[0])

    val steps = (1L..10L).map { collatzSteps(it) }
    println(steps)
    println(collatzSteps(27))

    var total = 0
    repeat(4) { total += it * it }
    println(total)
    var acc = ""
    repeat(3) { acc += "[$it]" }
    println(acc)

    val grown = generateSequence(1) { if (it < 100) it * 3 else null }
    println(grown.toList())
    println(generateSequence(0) { it + 7 }.first { it > 0 && it % 5 == 0 })
}
