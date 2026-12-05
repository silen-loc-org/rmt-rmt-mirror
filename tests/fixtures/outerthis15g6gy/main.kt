interface Builder {
    fun make(name: String): () -> String
}

open class Spec(val location: String) {
    val multi = object : Builder {
        override fun make(name: String): () -> String = { location + name }
    }
}

fun main() {
    println(Spec("q").multi.make("x")())
}
