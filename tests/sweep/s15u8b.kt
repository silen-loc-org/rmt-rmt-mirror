fun unref(n: Int): Int {
    var i = 0
    do {
        val a = i + 1
        i = a
        val b = i * 2
        println(b)
    } while (i < n)
    return i
}

fun main() {
    println(unref(3))
}
