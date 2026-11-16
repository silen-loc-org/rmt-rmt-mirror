interface Greeter { fun greet(): String }

class Box(val name: String) {
    fun make(prefix: String): Greeter = object : Greeter {
        override fun greet(): String = prefix + name
    }
    fun lam(suffix: String, n: Int): () -> String = { name + suffix + n }
}

fun run(x: Int): () -> Int {
    val y = x + 1
    return { y + x }
}

fun main() {
    val box = Box("b")
    println(box.make("p").greet())
    println(box.lam("s", 2)())
    println(run(3)())
}
