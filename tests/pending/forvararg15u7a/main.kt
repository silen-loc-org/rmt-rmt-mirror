fun sumVararg(vararg xs: Int): Int {
    var t = 0
    for (x in xs) t += x
    return t
}

fun main() {
    println(sumVararg(4, 5, 6))
    println(sumVararg())
}
