package q

data class Trace(val id: String, val sampled: String) {
    companion object {
        val ID = Header.lens { _, t -> listOf(t) }
        private val SAMPLED = Header.lens { _, t -> listOf(t + "!") }

        private fun set(): Trace.(String) -> String = { it + id + SAMPLED.name }

        private fun get(): BiSpec<String, String>.(String) -> Trace = { Trace(ID.get("a", it)[0], SAMPLED.name) }

        private val lens = Header.composite(get(), set())

        operator fun invoke(target: String): Trace = lens.get("x", target)[0]
    }
}

private fun make(): BiSpec<String, String>.(String) -> Trace = { Trace(it, "h") }

private fun keep(): Trace.(String) -> String = { it }

class Holder {
    private val lens = Header.composite(make(), keep())

    fun read(s: String): Trace = lens.get("n", s)[0]
}

fun main() {
    println(Trace("v"))
    println(Holder().read("w"))
}
