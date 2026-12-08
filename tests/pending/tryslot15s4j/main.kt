enum class SameSite { Strict, Lax, None }

class C {
    companion object {
        fun parseSameSite(s: String): SameSite? = try {
            SameSite.valueOf(s.lowercase().replaceFirstChar(Char::uppercaseChar))
        } catch (_: IllegalArgumentException) {
            null
        }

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
    println(C.parseSameSite("strict"))
    println(C.parseDate("x"))
}
