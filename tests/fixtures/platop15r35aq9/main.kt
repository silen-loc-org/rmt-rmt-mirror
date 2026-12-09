fun ai(n: Int) = Integer.valueOf(n)

fun loc(n: Int): Int {
    var v = Integer.valueOf(n)
    v = v + 1
    return v
}

fun mx(n: Int): Int = maxOf(ai(n), 3)

fun dbl(n: Int): Double = ai(n).toDouble()

fun pl(n: Int) {
    println(ai(n) + 1)
}

fun main() {
    println(loc(1))
    println(mx(2))
    println(dbl(3))
    pl(4)
}
