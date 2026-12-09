fun counter(): () -> Int { var c = 0; return { ++c } }
fun main() { val c = counter(); c(); c(); println(c()); val d = counter(); println(d()) }
