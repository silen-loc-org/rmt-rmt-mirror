package p

class Box(val x: String)

class Holder {
    companion object {
        private fun get(): Spec<String, String>.(String) -> Box = { Box(it) }
        private val lens = Spec<String, String>("h").composite(get())
        fun read(s: String): Box = lens.get.get("n", s)[0]
    }
}

fun main() {
    println(Holder.read("v").x)
}
