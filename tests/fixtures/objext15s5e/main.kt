object Dec {
    private fun String.dec(): String? = if (isEmpty()) null else this

    fun basic(value: String): String? =
        value.trim()
            .takeIf { it.startsWith("B") }
            ?.dec()
}

fun main() {
    println(Dec.basic("Ba"))
}
