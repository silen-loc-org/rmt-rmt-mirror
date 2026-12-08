object M {
    fun b() = Mapping { value: String ->
        value.trim()
            .takeIf { it.startsWith("B") }
            ?.trim()
            ?.safe()
            ?.length
    }

    private fun String.safe(): String? = try { this + "x" } catch (e: Exception) { null }
}

class Mapping(val f: (String) -> Int?)

fun main() { println(M.b().f("Bq")) }
