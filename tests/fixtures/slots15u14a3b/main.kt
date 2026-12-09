fun lengths(xs: Array<String>): Int {
    var s = 0
    for (x in xs) s += x.length
    return s
}

fun main() {
    println(lengths(arrayOf("x", "yz")))
}
