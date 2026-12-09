fun a() = Integer.valueOf(3)

fun p(n: Int) = Integer.valueOf(n)

fun t() = java.lang.Boolean.valueOf(true)

fun b(): Int = a() + 1

fun c(): Int = Integer.valueOf(3) + 1

fun d(): Boolean = Integer.valueOf(3) > 2

fun e(n: Int): Int = p(n) + p(n)

fun f(): Int = -a()

fun g(): Int {
    if (t()) return 1
    return 2
}

fun main() {
    println(b())
    println(c())
    println(d())
    println(e(4))
    println(f())
    println(g())
}
