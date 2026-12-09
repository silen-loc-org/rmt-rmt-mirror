private var count = 0
private var name: String = "a"

class Bump {
    fun go() {
        count = count + 5
        name = "b"
        println(count)
    }
}

fun main() {
    Bump().go()
    val f = { count = 9 }
    f()
    println(count)
    println(name)
}
