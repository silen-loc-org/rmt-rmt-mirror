class C {
    companion object {
        fun parseDate(s: String): String? {
            for (f in listOf("a", "b")) {
                try {
                    return f.let { it + s }
                } catch (_: Exception) {
                }
            }
            return null
        }
    }
}

fun main() {
    println(C.parseDate("x"))
}
