interface Greeter { fun greet(n: String) = "hello $n" }
class G : Greeter
fun main() { println(G().greet("x")) }
