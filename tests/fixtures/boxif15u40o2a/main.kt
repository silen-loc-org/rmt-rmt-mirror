fun retD(c: Boolean, a: Int, b: Int): Double? = if (c) a.toDouble() else b.toDouble()

fun retI(c: Boolean): Int? = if (c) 1 else 2

fun localI(c: Boolean): Int? {
    val x: Int? = if (c) 1 else 2
    return x
}

fun takeI(x: Int?) = x

fun argI(c: Boolean): Int? = takeI(if (c) 1 else 2)

fun elvisR(z: Int?, c: Boolean): Int? = z ?: if (c) 1 else 2

fun main() {
    println(retD(true, 1, 2))
    println(retI(false))
    println(localI(true))
    println(argI(false))
    println(elvisR(null, true))
}
