class C(val k: Int) {
    tailrec fun walk(n: Int): Int = if (n == 0) k else walk(n - 1)

    tailrec fun Int.countDown(): Int = if (this <= k) this else (this - 1).countDown()

    fun go(x: Int): Int = x.countDown()
}

class Counter(var steps: Int) {
    tailrec fun spin(): Int = if (steps > 3) steps else { steps++; spin() }
}

class Other {
    tailrec fun other(n: Int, e: Other): Int = if (n == 0) 0 else e.other(n - 1, this)
}

fun main() {
    println(C(5).walk(3))
    println(C(3).go(10))
    println(Counter(0).spin())
    println(Other().other(2, Other()))
}
