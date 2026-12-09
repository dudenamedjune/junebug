package shelf

import androidx.compose.ui.test.ExperimentalTestApi
import androidx.compose.ui.test.assertIsDisplayed
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.compose.ui.test.runComposeUiTest
import kotlin.test.Test

class ScreenTest {
    @OptIn(ExperimentalTestApi::class)
    @Test
    fun joinShowsErrorsThenConfirmation() = runComposeUiTest {
        var state = startJoin()
        setContent { NodeView(viewJoin(state), onEdit = { _, _ -> }, onToggle = { _, _ -> }, onPress = {}) }
        onNodeWithText("join the shelf").assertIsDisplayed()
        state = updateJoin(state, "submit")
        setContent { NodeView(viewJoin(state), onEdit = { _, _ -> }, onToggle = { _, _ -> }, onPress = {}) }
        onNodeWithText("name is required").assertIsDisplayed()
        onNodeWithText("email needs an @ and a dot").assertIsDisplayed()
        state = updateJoin(state, "edit", field = "name", value = "ada")
        state = updateJoin(state, "edit", field = "email", value = "ada@shelf.test")
        state = updateJoin(state, "toggle", field = "news", flag = true)
        setContent { NodeView(viewJoin(state), onEdit = { _, _ -> }, onToggle = { _, _ -> }, onPress = {}) }
        onNodeWithText("you are on the list").assertIsDisplayed()
        onNodeWithText("we will write to you").assertIsDisplayed()
    }

    @OptIn(ExperimentalTestApi::class)
    @Test
    fun searchFilters() = runComposeUiTest {
        val state = Search("river", "")
        setContent { NodeView(viewSearch(state), onEdit = { _, _ -> }, onToggle = { _, _ -> }, onPress = {}) }
        onNodeWithText("the river").assertIsDisplayed()
        onNodeWithText("1 book").assertIsDisplayed()
    }

    @OptIn(ExperimentalTestApi::class)
    @Test
    fun detailFailureThenRetry() = runComposeUiTest {
        var state = startDetail("missing").copy(status = "failed", error = "not found")
        setContent {
            NodeView(viewDetail(state), onEdit = { _, _ -> }, onToggle = { _, _ -> }, onPress = { state = startDetail("river") })
        }
        onNodeWithText("not found").assertIsDisplayed()
        onNodeWithText("retry").performClick()
        setContent { NodeView(viewDetail(startDetail("river")), onEdit = { _, _ -> }, onToggle = { _, _ -> }, onPress = {}) }
        onNodeWithText("loading the book").assertIsDisplayed()
    }
}
