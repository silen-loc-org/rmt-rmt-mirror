enum class Colour(val ansi: String) {
    Black("[30m"), Red("[31m"), Default("")
}

fun main() {
    println(Colour.Red.ansi + Colour.Default.name + Colour.values().size)
    println(Colour.Black.ordinal)
}
