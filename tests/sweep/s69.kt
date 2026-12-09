fun greet(name: String = "you", times: Int = 1) = "hi $name ".repeat(times)
fun main() { println(greet()); println(greet(times = 2, name = "x")) }
