fun show(u: UInt): String = u.toString(16)

fun main() {
    val u: UInt = 5u
    println(u.toString(2))
    println(255u.toString(16))
    println(show(4000000000u))
    println((-1).toUInt().toString(2))
}
