package p

import java.util.Collections
import java.util.Optional
class E {
 val a = Collections.singletonList("a")
 val b = ThreadLocal.withInitial { "x" }
 val c = Optional.of("x")
}
