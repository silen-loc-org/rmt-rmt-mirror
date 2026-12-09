inline fun <reified T> isA(x: Any) = x is T
fun main() { println(isA<String>("s")); println(isA<Int>("s")) }
