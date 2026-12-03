class Decision(val value: String) {
    companion object {
        val SAMPLE = Decision("1")
        private val VALID = listOf("1", "0")

        fun from(header: String?) =
            header?.takeIf { it in VALID }?.let(::Decision)
                ?: SAMPLE

        fun lambda(header: String?) = header?.takeIf { it.isNotEmpty() }?.let { Decision(it) } ?: SAMPLE

        fun text(header: String?): String = header?.trim()?.toString() ?: "none"
    }
}

fun main() {
    println(Decision.from("1").value)
    println(Decision.lambda("").value)
    println(Decision.text(" a "))
}
