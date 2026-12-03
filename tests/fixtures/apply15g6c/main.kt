class Cookie(val name: String, val value: String) {
    private fun attributes(): String = mutableListOf<String>().apply {
        add(name)
        add(value)
    }.joinToString("") { "; $it" }

    override fun toString(): String = attributes()
}

fun main() {
    println(Cookie("a", "b"))
}
