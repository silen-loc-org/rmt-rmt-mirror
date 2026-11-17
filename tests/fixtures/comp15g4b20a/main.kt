class Tag(val text: String) {
    companion object {
        fun named(text: String = "q"): Tag = Tag(text)

        val PLAIN = Tag("plain")
        val OTHER = Tag("other")
    }
}

fun main() {
    println(Tag.PLAIN.text)
    println(Tag.named().text)
}
