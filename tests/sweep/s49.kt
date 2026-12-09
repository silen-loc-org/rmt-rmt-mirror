val lazyV: String by lazy { println("init"); "v" }
fun main() { println(lazyV); println(lazyV) }
