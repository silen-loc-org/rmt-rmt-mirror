package p

class Types {
    fun load(): List<String> =
        loadRes<Types>("mime.types").reader().readLines().flatMap { line ->
            line.split('\t')
        }
}

fun main() {
    println(Types().javaClass.name)
}
