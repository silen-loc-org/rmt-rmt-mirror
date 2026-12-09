fun String.shout() = uppercase() + "!"
val String.half get() = substring(0, length / 2)
fun main() { println("hey".shout()); println("abcdef".half) }
