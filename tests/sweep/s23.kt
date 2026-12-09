object Counter { var n = 0; fun next() = ++n }
fun main() { Counter.next(); Counter.next(); println(Counter.n) }
