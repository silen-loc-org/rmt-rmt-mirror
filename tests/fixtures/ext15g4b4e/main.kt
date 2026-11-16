fun String.shout(): String = this + "!"

fun Int.twice(): Int = this * 2

fun main() {
    println("hi".shout())
    println(3.twice())
}
