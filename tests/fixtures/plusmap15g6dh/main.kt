package p

class CT(val value: String, val directives: List<Pair<String, String?>>) {
    fun toHeaderValue() = (
        listOf(value) +
            directives
                .map { it.first + (it.second?.let { "=$it" } ?: "") }
        ).joinToString("; ")
    fun two() = listOf(value) +
            directives
                .map { it.first }
}
