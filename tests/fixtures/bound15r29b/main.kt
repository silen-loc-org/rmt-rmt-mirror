open class Factory<D : CharSequence>(fn: (String) -> D, validation: Int? = null) {
    private val make: (String) -> D = fn
    fun build(s: String): D = make(s)
}

class Upper(text: String) : Factory<String>({ it.uppercase() })

fun main() {
    println(Upper("x").build("abc"))
}
