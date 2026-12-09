interface Greeter { fun name(): String; fun greet() = "Hello, ${name()}!" }
class En : Greeter { override fun name() = "Bob" }
fun main() { println(En().greet()) }
