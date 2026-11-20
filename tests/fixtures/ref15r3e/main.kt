class Tag(val text: String) {
    companion object {
        @JvmStatic
        fun of(text: String): Tag = Tag(text.trim())
    }
}

fun make(convert: (String) -> Tag, text: String): Tag = convert(text)

fun main() {
    println(make(Tag::of, " hi ").text)
}
