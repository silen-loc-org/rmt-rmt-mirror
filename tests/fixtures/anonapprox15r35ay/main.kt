interface Builder {
    fun required(name: String): String
}

open class Spec {
    open val multi = object : Builder {
        override fun required(name: String): String = "r" + name
    }
    private val hidden = object : Builder {
        override fun required(name: String): String = "h" + name
    }
    fun peek(): String = hidden.required("p")
}

val USE = Spec().multi.required("a")

fun main() {
    println(USE)
    println(Spec().peek())
}
