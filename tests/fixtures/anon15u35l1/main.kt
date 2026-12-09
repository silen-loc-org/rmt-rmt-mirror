// A non-private `var` of an anonymous object is written with its `setX` (`pt.x = 5`, `pt.x += pt.y`).
fun main() {
    val pt = object {
        var x = 1
        var y = 2
    }
    pt.x += pt.y
    println(pt.x)
    pt.y = 7
    println(pt.y)
}
