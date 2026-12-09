class C(val k: Int) {
    tailrec fun walk(n: Int): Int = if (n == 0) k else walk(n - 1)

    tailrec fun sumTo(n: Int, acc: Int): Int {
        if (n == 0) return acc + k
        return this.sumTo(n - 1, acc + n)
    }

    tailrec fun Int.countDown(): Int = if (this <= k) this else (this - 1).countDown()

    fun Int.plain(): Int = this + k
}

object O {
    var total = 0
    tailrec fun loop(n: Int) {
        total += n
        if (n > 0) loop(n - 1)
    }
}

class D(var steps: Int) {
    tailrec fun spin(): Int = if (steps > 3) steps else { steps++; spin() }
}

class E {
    tailrec fun other(n: Int, e: E): Int = if (n == 0) 0 else e.other(n - 1, this)
}

fun main() {
    println(D(0).spin())
    println(E().other(2, E()))
    println(C(5).walk(3))
    println(C(2).sumTo(4, 1))
    println(10.countDownFrom(C(3)))
    O.loop(3)
    println(O.total)
}

fun Int.countDownFrom(c: C): Int = with(c) { this@countDownFrom.countDown() }
