inline fun <reified R> t(x: Any): Boolean = x is R
fun main() { println(t<String>("a")) }
