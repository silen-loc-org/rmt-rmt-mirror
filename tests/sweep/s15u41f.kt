// Lambdas in initializers: `init` blocks of an object and of a class (several blocks, a constructor parameter
// captured), property initializers, a companion object property, a top-level property, and a method lambda.
object Table {
    val size: () -> Int = { 2 }
    init {
        val probe = { 10 }
        println("table " + probe())
    }
    init {
        val again = { 11 }
        println("table again " + again())
    }
    fun name(): String {
        val f = { "t" }
        return f()
    }
}

class Gauge(val scale: Int) {
    val read: () -> Int = { scale * 3 }
    init {
        val check = { scale + 1 }
        println("gauge " + check())
    }
    val other = listOf({ scale }, { scale * 2 })
}

class Factory {
    companion object {
        val make: () -> String = { "made" }
    }
}

val shared: () -> Int = { 42 }

fun main() {
    println(Table.size())
    println(Table.name())
    val g = Gauge(4)
    println(g.read())
    println(g.other.size)
    println(Factory.make())
    println(shared())
}
