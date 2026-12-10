// `Delegates.observable(null)` of a `var s: String?`: the type argument is the property's `String?`, not
// `Nothing?`. Row 15r44a1a2e.
import kotlin.properties.Delegates

class Named {
    var s: String? by Delegates.observable(null) { _, old, new -> println("s $old $new") }
}

fun main() {
    val n = Named()
    n.s = "x"
    n.s = null
    println(n.s)
}
