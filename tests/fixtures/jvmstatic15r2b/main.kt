class Tag(val text: String) {
    companion object {
        @JvmStatic
        fun of(text: String): Tag = Tag(text.trim())
    }
}

fun main() {
    println(Tag.of(" hi ").text)
}
