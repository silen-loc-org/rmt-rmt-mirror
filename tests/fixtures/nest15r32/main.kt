interface Event {
    companion object {
        class Failure(val message: String) : Event
    }
}

class Marker {
    companion object {
        class Tag(val code: Int) {
            fun twice(): Int = code * 2
        }
    }
}

fun main() {
    println(Marker.Companion.Tag(4).twice())
}
