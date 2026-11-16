class Body(val text: String)

sealed class BodyMode : (String) -> Body {
    data object Memory : BodyMode() {
        override fun invoke(stream: String): Body = Body(stream)
    }

    data object Stream : BodyMode() {
        override fun invoke(stream: String): Body = Body(stream + "!")
    }
}

fun main() {
    println(BodyMode.Memory("abc").text)
    println(BodyMode.Stream("abc").text)
}
