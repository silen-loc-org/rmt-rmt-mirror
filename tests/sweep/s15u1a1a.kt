import kotlin.math.abs

fun absArray(): String {
    val a = Array(3, ::abs)
    return a.joinToString()
}

fun absSum(): Int {
    val a = Array(4, ::abs)
    var total = 0
    for (x in a) total += x
    return total
}

fun main() {
    println(absArray())
    println(absSum())
    val b = Array(2, ::abs)
    println(b[1] + 10)
}
