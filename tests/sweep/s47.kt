fun String.twice() = this + this
val Int.sq get() = this * this
fun main() { println("ab".twice()); println(5.sq) }
